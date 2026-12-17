fun show() {
    val n: Number = 6
    val c: Comparable<Int> = 7
    val a: Any? = 5
    val s: java.io.Serializable = 8
    val i: Int? = 9
    val nn: Number? = 10
    val d: Number = 3.5
    val ch: Comparable<Char> = 'x'
    val cs: CharSequence = "abc"
    val any: Any = 11
    println(n)
    println(c)
    println(a)
    println(s)
    println(i)
    println(nn)
    println(d)
    println(ch)
    println(cs)
    println(any)
}

fun run2() {
    var c: Comparable<Int> = 7
    println(c)
    var n: Number = 6
    println(n)
}

fun main() {
    show()
    run2()
}
