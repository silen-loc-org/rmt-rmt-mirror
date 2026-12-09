fun pick(n: Int): String = when { n == 1 -> "a"; n == 2 || n == 5 -> "b"; n == 100 -> "c"; else -> "d" }
fun stmt(n: Int) {
    when {
        n == 0 -> { println("zero") }
        n == 1 -> println("one")
        n == 2 -> println("two")
    }
}
fun ch(c: Char): Int {
    var r = 0
    for (i in 0..2) r += when { c == 'a' -> i; c == 'b' || c == 'z' -> 10; else -> 0 }
    return r
}
fun local(): Int {
    var n = 3
    n = n + 1
    return when { n == 1 -> 10; n == 4 -> 20; else -> 0 }
}
fun main() {
    println(pick(1)); println(pick(5)); println(pick(7)); println(pick(100))
    stmt(0); stmt(1); stmt(2); stmt(3)
    println(ch('a')); println(ch('z')); println(ch('q'))
    println(local())
}
