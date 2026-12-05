package p

interface Req {
    fun queries(name: String): List<String?>
}

fun a(r: Req, n: String): Boolean = r.queries(n).isEmpty()

fun b(xs: List<String>): Boolean = xs.isEmpty()

fun c(r: Req, n: String): Boolean = r.queries(n).isNotEmpty()
