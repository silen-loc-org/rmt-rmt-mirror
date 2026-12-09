
fun outer(k: Int): Int {
    var total = 0
    tailrec fun f(n: Int, acc: Int): Int = if (n == 0) acc else f(n - 1, acc + k)
    total = f(3, 0)
    return total
}

fun unitLoop(s: String) {
    tailrec fun say(i: Int) {
        if (i == 0) return
        println(s)
        say(i - 1)
    }
    say(2)
}

fun main() {
    println(outer(2))
    unitLoop("hi")
}
