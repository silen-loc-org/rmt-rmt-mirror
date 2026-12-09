class Req(val a: String) {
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

class H {
    private fun toRequest(m: String?, raw: String?, path: String, hs: Map<String, List<String>>): Req? =
        m?.let {
            Req.create(it, raw?.let { r -> r } ?: path)
                .headers(hs.toList().flatMap { (k, v) -> listOf(k to v.first()) })
        }
}

fun main() {
    println(H().toString())
}
