/*
 * Lớp mỏng C quanh libjpeg 9 đã link sẵn trong MuPDF: đọc hệ số DCT, cho Rust sửa tại chỗ, ghi lại luồng JPEG
 * (Huffman tối ưu) với bảng lượng tử gốc. Rust không phải khai báo các cấu trúc libjpeg: ABI nằm hết ở đây.
 *
 * Lỗi libjpeg (error_exit) nhảy về setjmp ở từng hàm vào; không lỗi nào lọt sang phía Rust.
 * Bộ nhớ libjpeg của MuPDF đi qua jpeg_cust_mem_data (client_data), nên ở đây gắn malloc/free.
 */
#include <setjmp.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "jinclude.h"
#include "jpeglib.h"

/* Bố cục khớp mupdf/source/fitz/jmemcust.h của MuPDF (kiểm bằng test vòng đi-về). */
typedef void *backing_store_ptr;
typedef struct {
	long (*j_mem_init)(j_common_ptr cinfo);
	void (*j_mem_term)(j_common_ptr cinfo);
	long (*j_mem_avail)(j_common_ptr cinfo);
	void *(*j_mem_get_small)(j_common_ptr cinfo, size_t size);
	void (*j_mem_free_small)(j_common_ptr cinfo, void *object, size_t size);
	void *(*j_mem_get_large)(j_common_ptr cinfo, size_t size);
	void (*j_mem_free_large)(j_common_ptr cinfo, void *object, size_t size);
	void (*j_mem_open_backing_store)(j_common_ptr cinfo, backing_store_ptr info, long total_bytes_needed);
	void *priv;
} cust_mem;

#define TP_TOI_DA 4

typedef struct {
	int32_t h, v;
	int32_t dct_h, dct_v;
	uint32_t rong_khoi, cao_khoi;
	uint16_t luong_tu[64];
} SuaJpegTp;

typedef struct {
	uint32_t rong, cao;
	int32_t so_tp, khong_gian, luy_tien, h_max, v_max;
	SuaJpegTp tp[TP_TOI_DA];
} SuaJpegInfo;

typedef struct {
	struct jpeg_error_mgr pub; /* phải đứng đầu */
	jmp_buf jb;
	char msg[JMSG_LENGTH_MAX];
} loi_mgr;

typedef struct SuaJpeg {
	struct jpeg_decompress_struct src;
	struct jpeg_compress_struct dst;
	loi_mgr err;
	cust_mem mem_src, mem_dst;
	jvirt_barray_ptr *coef;
	unsigned char *out_buf;
	unsigned long out_size;
	int src_tao, dst_tao;
} SuaJpeg;

static void *cap_phat(j_common_ptr c, size_t n) { (void)c; return malloc(n); }
static void giai_phong(j_common_ptr c, void *p, size_t n) { (void)c; (void)n; free(p); }

static void nap_bo_nho(cust_mem *m)
{
	memset(m, 0, sizeof *m);
	m->j_mem_get_small = cap_phat;
	m->j_mem_free_small = giai_phong;
	m->j_mem_get_large = cap_phat;
	m->j_mem_free_large = giai_phong;
}

static void bao_loi(j_common_ptr cinfo)
{
	loi_mgr *e = (loi_mgr *)cinfo->err;
	(*cinfo->err->format_message)(cinfo, e->msg);
	longjmp(e->jb, 1);
}

static void im_lang(j_common_ptr cinfo) { (void)cinfo; }

static void chep_loi(char *dich, size_t cap, const char *nguon)
{
	if (!dich || cap == 0)
		return;
	snprintf(dich, cap, "%s", nguon);
}

static void dat_loi_mgr(SuaJpeg *h)
{
	h->src.err = jpeg_std_error(&h->err.pub);
	h->err.pub.error_exit = bao_loi;
	h->err.pub.output_message = im_lang;
	h->err.msg[0] = 0;
}

void sua_jpeg_dong(SuaJpeg *h)
{
	if (!h)
		return;
	if (setjmp(h->err.jb) == 0) {
		if (h->dst_tao)
			jpeg_destroy_compress(&h->dst);
		if (h->src_tao)
			jpeg_destroy_decompress(&h->src);
	}
	free(h->out_buf);
	free(h);
}

SuaJpeg *sua_jpeg_mo(const uint8_t *data, size_t n, char *loi, size_t cap_loi)
{
	SuaJpeg *h = (SuaJpeg *)calloc(1, sizeof(SuaJpeg));
	if (!h) {
		chep_loi(loi, cap_loi, "hết bộ nhớ");
		return NULL;
	}
	dat_loi_mgr(h);
	nap_bo_nho(&h->mem_src);
	h->src.client_data = &h->mem_src;
	if (setjmp(h->err.jb)) {
		chep_loi(loi, cap_loi, h->err.msg);
		sua_jpeg_dong(h);
		return NULL;
	}
	jpeg_create_decompress(&h->src);
	h->src_tao = 1;
	jpeg_mem_src(&h->src, data, (unsigned long)n);
	if (jpeg_read_header(&h->src, TRUE) != JPEG_HEADER_OK) {
		chep_loi(loi, cap_loi, "không đọc được đầu JPEG");
		sua_jpeg_dong(h);
		return NULL;
	}
	if (h->src.data_precision != 8 || h->src.num_components < 1 || h->src.num_components > TP_TOI_DA) {
		chep_loi(loi, cap_loi, "JPEG không phải 8 bit hoặc quá nhiều thành phần");
		sua_jpeg_dong(h);
		return NULL;
	}
	h->coef = jpeg_read_coefficients(&h->src);
	if (!h->coef) {
		chep_loi(loi, cap_loi, "không đọc được hệ số DCT");
		sua_jpeg_dong(h);
		return NULL;
	}
	return h;
}

int sua_jpeg_thong_tin(SuaJpeg *h, SuaJpegInfo *o, char *loi, size_t cap_loi)
{
	int i;
	memset(o, 0, sizeof *o);
	o->rong = h->src.image_width;
	o->cao = h->src.image_height;
	o->so_tp = h->src.num_components;
	o->khong_gian = (int)h->src.jpeg_color_space;
	o->luy_tien = h->src.progressive_mode ? 1 : 0;
	o->h_max = h->src.max_h_samp_factor;
	o->v_max = h->src.max_v_samp_factor;
	for (i = 0; i < h->src.num_components; i++) {
		jpeg_component_info *c = &h->src.comp_info[i];
		if (!c->quant_table) {
			chep_loi(loi, cap_loi, "thiếu bảng lượng tử");
			return 0;
		}
		o->tp[i].h = c->h_samp_factor;
		o->tp[i].v = c->v_samp_factor;
		o->tp[i].dct_h = c->DCT_h_scaled_size;
		o->tp[i].dct_v = c->DCT_v_scaled_size;
		o->tp[i].rong_khoi = c->width_in_blocks;
		o->tp[i].cao_khoi = c->height_in_blocks;
		memcpy(o->tp[i].luong_tu, c->quant_table->quantval, sizeof o->tp[i].luong_tu);
	}
	return 1;
}

/* Con trỏ tới hàng khối `hang` của thành phần `tp` (rong_khoi * 64 hệ số, thứ tự tự nhiên), ghi được. */
int16_t *sua_jpeg_hang(SuaJpeg *h, int tp, uint32_t hang)
{
	JBLOCKARRAY a;
	if (tp < 0 || tp >= h->src.num_components || hang >= h->src.comp_info[tp].height_in_blocks)
		return NULL;
	if (setjmp(h->err.jb))
		return NULL;
	a = (*h->src.mem->access_virt_barray)((j_common_ptr)&h->src, h->coef[tp], hang, 1, TRUE);
	return (int16_t *)a[0];
}

/* Mã lại toàn bộ: bảng lượng tử gốc, Huffman tối ưu, giữ baseline/progressive và restart interval. */
int sua_jpeg_ghi(SuaJpeg *h, const uint8_t **out, size_t *n, char *loi, size_t cap_loi)
{
	free(h->out_buf);
	h->out_buf = NULL;
	h->out_size = 0;
	nap_bo_nho(&h->mem_dst);
	h->dst.err = &h->err.pub;
	h->dst.client_data = &h->mem_dst;
	if (setjmp(h->err.jb)) {
		chep_loi(loi, cap_loi, h->err.msg);
		return 0;
	}
	jpeg_create_compress(&h->dst);
	h->dst_tao = 1;
	jpeg_mem_dest(&h->dst, &h->out_buf, &h->out_size);
	jpeg_copy_critical_parameters(&h->src, &h->dst);
	h->dst.arith_code = FALSE;
	h->dst.optimize_coding = TRUE;
	h->dst.restart_interval = h->src.restart_interval;
	h->dst.restart_in_rows = 0;
	if (h->src.progressive_mode)
		jpeg_simple_progression(&h->dst);
	jpeg_write_coefficients(&h->dst, h->coef);
	jpeg_finish_compress(&h->dst);
	jpeg_destroy_compress(&h->dst);
	h->dst_tao = 0;
	*out = h->out_buf;
	*n = (size_t)h->out_size;
	return 1;
}

/*
 * Như sua_jpeg_ghi nhưng chỉ giữ thành phần 0 (Y của JPEG YCbCr) và ghi thành JPEG xám 1 thành phần:
 * hệ số Y + bảng lượng tử Y giữ nguyên, nên giải mã ra đúng kênh sáng của ảnh gốc. Chỉ nhận nguồn YCbCr.
 */
int sua_jpeg_ghi_xam(SuaJpeg *h, const uint8_t **out, size_t *n, char *loi, size_t cap_loi)
{
	free(h->out_buf);
	h->out_buf = NULL;
	h->out_size = 0;
	if (h->src.jpeg_color_space != JCS_YCbCr || h->src.num_components != 3) {
		chep_loi(loi, cap_loi, "nguồn không phải JPEG YCbCr");
		return 0;
	}
	nap_bo_nho(&h->mem_dst);
	h->dst.err = &h->err.pub;
	h->dst.client_data = &h->mem_dst;
	if (setjmp(h->err.jb)) {
		chep_loi(loi, cap_loi, h->err.msg);
		return 0;
	}
	jpeg_create_compress(&h->dst);
	h->dst_tao = 1;
	jpeg_mem_dest(&h->dst, &h->out_buf, &h->out_size);
	jpeg_copy_critical_parameters(&h->src, &h->dst);
	h->dst.num_components = 1;
	h->dst.jpeg_color_space = JCS_GRAYSCALE;
	h->dst.comp_info[0].h_samp_factor = 1;
	h->dst.comp_info[0].v_samp_factor = 1;
	h->dst.write_JFIF_header = TRUE;
	h->dst.write_Adobe_marker = FALSE;
	h->dst.arith_code = FALSE;
	h->dst.optimize_coding = TRUE;
	h->dst.restart_interval = h->src.restart_interval;
	h->dst.restart_in_rows = 0;
	if (h->src.progressive_mode)
		jpeg_simple_progression(&h->dst);
	jpeg_write_coefficients(&h->dst, h->coef);
	jpeg_finish_compress(&h->dst);
	jpeg_destroy_compress(&h->dst);
	h->dst_tao = 0;
	*out = h->out_buf;
	*n = (size_t)h->out_size;
	return 1;
}
