class R(val h: String?) {
    fun header(n: String): String? = h
    fun body(b: String): R = R(b)
}

fun f(r: R): R =
    r.header("e")
        ?.let { if (it.contains("gzip")) it else null }
        ?.let { r.body(it + "x") } ?: r

fun g(r: R): R =
    r.let { response ->
        response.header("e")
            ?.let { if (it.contains("gzip")) it else null }
            ?.let { response.body("y") } ?: response
    }

fun main() {
    println(f(R("gzip")).h)
    println(g(R("a")).h)
}
