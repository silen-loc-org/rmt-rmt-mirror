// Row 15u5c2: a value class of the module in a template, alone, with text, and nullable: its toString-impl.
@JvmInline
value class W(val x: String)

fun show(w: W) {
    println("p $w")
    println(w.toString())
}

fun opt(w: W?) {
    println("q $w")
}

fun main() {
    val v = W("ab")
    println("x $v y")
    println(v)
    println("$v")
    val n: W? = W("cd")
    println("x $n y")
    println(n)
    show(v)
    opt(n)
    opt(null)
}
