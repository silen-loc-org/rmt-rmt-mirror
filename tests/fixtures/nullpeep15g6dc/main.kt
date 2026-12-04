package p

fun f(v: String?, n: String) = if (v == null) emptyMap() else mapOf(n to v)
fun g(v: String?) = if (v == null) 0 else v.length
fun h(v: String?, n: String) = if (v == null) "" else n + v
fun k(v: String?, n: String): Pair<String, String>? = if (v == null) null else n to v
fun <T : Any> m(v: T?, n: String) = if (v == null) emptyMap() else mapOf(n to v)
fun q(v: String?) = if (v != null) v.length else 0
object K { val k: String = "k" }
fun r(v: String?): Int {
    val x = v
    if (x == null) return 0
    return x.length
}
fun s(v: String?, w: String?) = if (v != null && w != null) v + w else ""
fun t(v: String?) = if (v == null) "" else K.k + v
