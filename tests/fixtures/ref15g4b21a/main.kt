class Cookie(val name: String) {
    fun keyValue(): String = name + "=x"
}

fun pick(): (Cookie) -> String = Cookie::keyValue

fun main() {
    println(pick()(Cookie("a")))
}
