fun String.startsWithX(prefix: String, flag: Boolean = true): Boolean = startsWith(prefix) == flag

fun String.endsWithY(suffix: String): Boolean = endsWith(suffix)

class Holder(val text: String) {
    fun check(f: (String) -> Boolean): Boolean = f("abc")
    fun test(s: String): Boolean = check(s::startsWithX)
    fun ends(s: String): Boolean = check(s::endsWithY)
}

fun main() {
    println(Holder("x").test("ab"))
    println(Holder("x").ends("c"))
}
