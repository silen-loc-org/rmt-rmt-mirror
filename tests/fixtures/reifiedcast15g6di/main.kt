package p

fun f(c: Class<*>) = c.`package`.name.replace('.', '/')
inline fun <reified T> g() = T::class.java.`package`.name.replace('.', '/')
fun h(c: Class<*>) = "x${c.`package`.name.replace('.', '/')}"
inline fun <reified T> k() = "x${T::class.java.`package`.name.replace('.', '/')}"
fun e1(s: String?, n: String): String = s ?: error("missing '$n' here")
fun e3(s: String?, m: String): String = s ?: error(m)
fun e4(s: String?, m: Int): String = s ?: error(m)
fun e6(s: String?): String = s ?: error("const")
fun e7(s: String?, n: String): String {
    val x = s ?: error("missing '$n'")
    return x
}
