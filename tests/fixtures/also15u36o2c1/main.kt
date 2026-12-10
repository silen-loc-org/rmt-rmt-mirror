// `let` on a primitive `also` as a `val` initializer or a statement, for an `Int` or `Char` receiver (row 15u36o2c1):
// the `let` parameter's store is on the receiver's line again. Derived from kotlinc output (probe `p1` and the grid).
fun a1() {
    val r = 5.also { }.let { it + 1 }
    println(r)
}

fun a2() {
    val x = 5
    val r = x.also { }.let { it + 1 }
    println(r)
}

fun a3() {
    'k'.also { }.let { it.code + 1 }
    println("end")
}

fun a4() {
    val c = 'k'
    c.also { }.let { it.code + 1 }
    println("end")
}

fun main() {
    a1()
    a2()
    a3()
    a4()
}
