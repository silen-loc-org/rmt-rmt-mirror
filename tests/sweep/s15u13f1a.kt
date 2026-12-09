fun show(v: UInt) {
    println(v)
}

fun show2(v: ULong) {
    println("$v")
}

fun main() {
    show(7u)
    show(4000000000u)
    show2(18000000000000000000uL)
    show2(5uL)
    val u: UInt = 3000000000u
    val l = 18000000000000000000uL
    print(u)
    println("")
    println("$u and $l")
    println(u.toString() + l.toString())
    println(listOf(u, 5u))
    println(listOf(l).first())
    println(listOf(4000000000u).first())
}
