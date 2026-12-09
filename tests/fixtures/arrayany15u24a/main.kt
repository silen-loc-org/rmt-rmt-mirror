fun explicit() {
    val a = arrayOf<Any>(1, 2, 3)
    a[0] = "x"
    println(a[0])
}

fun inferred() {
    val b: Array<Any> = arrayOf(1, 2)
    b[1] = "y"
    println(b[1])
}

fun charSequence() {
    val c: Array<CharSequence> = arrayOf("a")
    c[0] = StringBuilder("b")
    println(c[0])
}

fun number() {
    val d = arrayOf<Number>(1, 2.0)
    d[0] = 3.0
    println(d[0])
}

fun nullable() {
    val e = arrayOf<Any?>(null, 1)
    e[0] = "z"
    println(e[0])
}

fun literal() {
    println(arrayOf<Any>(1, 2)[1])
    println(listOf<Any>(1, "a"))
    println(mutableListOf<Any>(1))
}

fun main() {
    explicit()
    inferred()
    charSequence()
    number()
    nullable()
    literal()
}
