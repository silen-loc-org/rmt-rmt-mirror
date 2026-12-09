tailrec fun gcd(a: Int, b: Int): Int = if (b == 0) a else gcd(b, a % b)

tailrec fun sumTo(n: Int, acc: Int): Int {
    if (n == 0) return acc
    return sumTo(n - 1, acc + n)
}

tailrec fun pick(n: Int, k: Int): Int = when {
    n <= 0 -> k
    n % 2 == 0 -> pick(n - 1, k + 1)
    else -> pick(n - 1, k * 2)
}

tailrec fun Int.down(): Int = if (this == 0) 0 else (this - 1).down()

tailrec fun nonTail(n: Int): Int = if (n == 0) 0 else 1 + nonTail(n - 1)

tailrec fun mix(n: Int, acc: Int): Int {
    if (n == 0) return acc
    if (n % 2 == 0) return mix(n - 1, acc + 1)
    return 1 + mix(n - 1, acc)
}

tailrec fun len(s: String, n: Int): Int = if (n == 0) s.length else len(s, n - 1)

fun main() {
    println(gcd(84, 36))
    println(sumTo(4, 0))
    println(pick(5, 1))
    println(5.down())
    println(nonTail(3))
    println(mix(5, 0))
    println(len("abc", 2))
}
