fun apply1(f: (Int) -> Int, x: Int): Int = f(x)

fun plus(x: Int): Int = +x

fun main() {
    val neg = Int::unaryMinus
    val inv = Int::inv
    val pos = Int::unaryPlus
    println(neg(5))
    println(inv(5))
    println(pos(5))
    println(apply1(Int::unaryMinus, 7))
    println(apply1(Int::inv, 7))
    println(apply1(Int::unaryPlus, 7))
    println(plus(9))
}
