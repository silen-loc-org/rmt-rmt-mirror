@JvmInline
value class W(val x: String)

fun show(w: W) {
    println("p $w")
    println(w)
    println(w.toString())
}

fun opt(w: W?) {
    println("q $w")
    println(w)
}

fun main() {
    val v = W("ab")
    println("x $v y")
    println(v)
    println(v.toString())
    println("$v")
    val n: W? = W("cd")
    println("x $n y")
    println("$n")
    println(n)
    show(v)
    opt(n)
    opt(W("yy"))
    opt(null)
}
