// `let` on a primitive `also` as a `val` initializer or a statement, `Int` and `Char` receivers (row 15u36o2c1).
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
    val q = 9.also { }.let { it + 2 }
    println(q)
}
