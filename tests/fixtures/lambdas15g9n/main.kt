fun a(x: String?, y: String): String = (x?.let { y.let { it + x } } ?: y).trim()

fun b(x: String?, y: String): String = (x?.let {
    y.let {
        it + x
    }
} ?: y).trim()

fun c(x: String?, y: String): String = (x?.let {
    y.let { it + x }
} ?: y).trim()

class R(val h: String?) {
    fun replace(a: String, b: String): R = R(a + b)
    fun remove(a: String): R = R(a)
}

fun f(x: String?, r: R, len: Long?): R = (x?.let {
    r.replace("a", it).let {
        when {
            it.h != null && len != null ->
                it.replace("content-length", len.toString())

            it.h != null && len == null ->
                it.remove("content-length")

            else -> it
        }
    }
} ?: r)

class P(val x: Int) {
    override fun toString() = "P"
}

fun s1(a: String, n: Long) = a + n.toString()
fun s2(a: String, p: P) = a + p.toString()
fun s3(a: String, n: Int) = "$a${n.toString()}"
fun s4(a: String, p: P?) = a + p.toString()
fun s5(a: String, b: String) = a + b.toString()

class Compression(val encoding: String?) {
    fun apply(request: String): String = (encoding?.let { request + it } ?: request).trim()

    fun apply(response: Int): String = (encoding?.let {
        response.toString().let {
            when {
                it.length > 1 -> it + encoding
                else -> it
            }
        }
    } ?: response.toString())
}

fun main() {
    println(a("a", "b") + b(null, "c") + c("x", "y"))
    println(f("a", R("x"), 1L).h)
    println(s1("a", 1L) + s2("b", P(1)) + s3("c", 2) + s4("d", null) + s5("e", "f"))
    println(Compression("gz").apply("x ") + Compression(null).apply(12))
}
