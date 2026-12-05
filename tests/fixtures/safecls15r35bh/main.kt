class Req(val text: String)

fun pick(value: Any?): String? = (value as? Req)?.text

fun main() {
    println(pick(Req("a")))
    println(pick("b"))
}
