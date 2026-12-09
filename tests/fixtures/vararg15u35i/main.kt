// A named vararg argument given an array.
fun describe(name: String, age: Int = 0, vararg extra: String): String =
    "$name/$age/${extra.size}/${extra.joinToString(",")}"

fun main() {
    println(describe("cy", extra = arrayOf("p", "q")))
    println(describe("dee", 3, extra = arrayOf("r")))
    println(describe("ann"))
}
