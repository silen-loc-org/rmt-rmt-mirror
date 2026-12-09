tailrec fun vsum(n: Int, vararg xs: Int): Int = if (n == 0) xs.size else vsum(n - 1, 1, 2)

tailrec fun vdefault(n: Int, vararg xs: Int): Int = if (n == 0) xs.size else vdefault(n - 1)

tailrec fun vlast(n: Int, acc: Int, vararg xs: Int): Int = if (n == 0) acc + xs.size else vlast(n - 1, acc + 1, n, n)

fun main() {
    println(vsum(3))
    println(vdefault(2, 1, 2))
    println(vlast(2, 0))
}
