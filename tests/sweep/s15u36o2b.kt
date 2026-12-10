// `also` on a primitive as a statement (row 15u36o2b): a `Long` or `Double` receiver is loaded and popped.
fun b1() {
    5L.also { println("x") }
}

fun b2() {
    2.5.also { println(it) }
}

fun b3() {
    5.also { println("y") }
}

fun main() {
    b1()
    b2()
    b3()
}
