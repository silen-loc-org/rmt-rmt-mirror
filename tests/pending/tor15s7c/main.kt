class Req(val a: String) {
    fun body(x: Int): Req = this
    fun headers(l: List<Pair<String, String>>): Req = this
    companion object {
        fun create(a: String, q: String?): Req = Req(a + q)
    }
}

class U(val p: String) {
    fun query(q: String): U = U(p + q)
    companion object {
        fun of(s: String): U = U(s)
    }
}

class H(private val h: (Req) -> Any?) {
    private fun toRequest(m: String?, raw: String?, path: String, hs: Map<String, List<String>>): Req? =
        m?.let {
            Req.create(it, raw?.let { r -> U.of(path).query(r).p } ?: path)
                .body(1)
                .headers(hs.toList().flatMap { (k, v) -> v.map { k to it } })
        }
}

fun main() {
    println(H({ it }).toString())
}
