fun total(n: Int): Int {
    var sum = 0
    var i = 1
    while (i <= n) {
        sum = sum + i
        i = i + 1
    }
    return sum
}

fun countdown(n: Int) {
    val start = n
    for (k in 1..3) {
        println(start - k)
    }
}

fun main() {
    println(total(4))
    countdown(10)
}
