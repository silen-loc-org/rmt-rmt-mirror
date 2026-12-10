// `also` on a primitive as the receiver of `toString()` (row 15u36o2c): in a statement, a local, a `println` argument,
// a `return`, and after another `also` statement (its slot is not a gap).
fun r1(): String {
    val xl = 7L
    return xl.also { println(it) }.toString()
}

fun r2(): String {
    val s = 2.5.also { }.toString()
    return s + "!"
}

fun main() {
    println(3.also { }.toString())
    val c = 'k'.also { }.toString()
    println(c)
    println(r1())
    println(r2())
    val d = 9.also { }.toString()
    println(d.length)
    5L.also { println("l") }.toString()
}
