// `also` on a primitive as the receiver of `toString()` (row 15u36o2c): kotlinc gives `String.valueOf` its own line entry.
fun a1(): String {
    val s = 5.also { }.toString()
    return s
}

fun a2(): String {
    val xl = 7L
    return xl.also { println(it) }.toString()
}

fun a3(): String {
    val xd = 2.5
    val s = xd.also { }.toString()
    return s + "!"
}

fun main() {
    println(a1())
    println(a2())
    println(a3())
    val c = 'k'.also { }.toString()
    println(c)
    println(3.also { }.toString())
}
