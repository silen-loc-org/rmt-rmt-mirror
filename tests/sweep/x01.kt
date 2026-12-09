tailrec fun gcd(a: Int, b: Int): Int = if (b == 0) a else gcd(b, a % b)
fun main() { println(gcd(84, 36)); println(gcd(17, 5)) }
