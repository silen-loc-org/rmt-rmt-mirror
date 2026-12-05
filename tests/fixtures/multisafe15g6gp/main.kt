class R(val h: String?) { fun with(n: String, v: String): R = R(v); fun header(n: String): String? = h }
fun s2(next: (R) -> Int): (R) -> Int = {
    next(it.header("host")
        ?.let { host -> it.with("X", host) }
        ?: it
    )
}
fun s3(r: R): R =
    r.header("host")
        ?.let { host -> r.with("X", host) }
        ?: r
fun s4(r: R): R? =
    r.header("host")
        ?.let { host -> r.with("X", host) }
fun mc1(r: R): Int? =
    r.header("h")
        ?.length
fun md1(r: R): R? =
    r.h
        ?.let { r.with("Y", it) }
fun me1(s: String?): Int? =
    s
        ?.length
fun mf1(r: R): String =
    r.header("h")
        ?: "x"
fun mg1(r: R): R =
    r.header("h")?.let { r.with("Y", it) }
        ?: r

fun main() { println(s3(R("a")).h); println(s4(R(null))); println(mc1(R("abc"))); println(me1(null)) }
