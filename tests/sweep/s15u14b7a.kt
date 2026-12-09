tailrec fun sumTo(n: Int, acc: Int): Int {
    if (n == 0) return acc
    return sumTo(n - 1, acc + n)
}

tailrec fun mix(n: Int, acc: Int): Int {
    if (n == 0) return acc
    if (n % 2 == 0) return mix(n - 1, acc + 1)
    return 1 + mix(n - 1, acc)
}

tailrec fun len(s: String, n: Int): Int = if (n == 0) s.length else len(s, n - 1)

tailrec fun Int.countDownTo(k: Int): Int = if (this <= k) this else (this - 2).countDownTo(k)

fun main() {
    println(sumTo(10, 0))
    println(mix(7, 0))
    println(len("hello", 3))
    println(21.countDownTo(4))
}
