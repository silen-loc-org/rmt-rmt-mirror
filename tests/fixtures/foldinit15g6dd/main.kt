package p

class Req(val h: Map<String, String>) { fun header(n: String): String? = h[n] }
class Resp(val h: Map<String, String>) { fun header(n: String, v: String) = Resp(h + (n to v)) }

fun a(xs: List<String>): String = listOf(1).fold(xs.last()) { acc, i -> acc + i }
fun b(f: (Int) -> String): String = listOf(1).fold(f(1)) { acc, i -> acc + i }
fun e(f: (Int) -> String, xs: Array<String>): String = xs.fold(f(1)) { acc, s -> acc + s }
inline fun <T> my2(t: T, g: (T) -> T): T = g(t)
fun j(f: (Int) -> String): String = my2(f(1)) { it }
fun k(xs: List<String>): String = my2(xs.last()) { it }

fun copy(headers: Array<String>, next: (Req) -> Resp): (Req) -> Resp = { request ->
    headers.fold(next(request)) { memo, name ->
        request.header(name)?.let { memo.header(name, it) } ?: memo
    }
}
