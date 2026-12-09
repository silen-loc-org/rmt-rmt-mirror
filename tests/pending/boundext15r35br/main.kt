class Holder(val text: String) {
    fun check(f: (String) -> Boolean): Boolean = f("abc")
    fun test(s: String): Boolean = check(s::startsWith)
}

fun main() {
    println(Holder("x").test("ab"))
    println(Holder("x").check("ab"::startsWith))
}
