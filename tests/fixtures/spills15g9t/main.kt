fun d(s: String) = s
fun d2(a: String, s: String) = s + a
fun a(m: String?) = d("x" + (m?.let { " caused by $it" } ?: ""))
fun c(m: String?) = d("x" + m?.let { it.length })
fun f(m: String?) = d("x" + (m.let { "$it" }))
fun g(x: String, m: String) = d2(x, m.let { it })
fun h(x: String, m: String?) = d2(x, m.orEmpty())
fun j(x: String, m: List<String>) = d2(x, m.joinToString { it })

fun main() {
    println(a("m") + c("n") + f("o") + g("p", "q") + h("r", null) + j("s", listOf("t")))
}
