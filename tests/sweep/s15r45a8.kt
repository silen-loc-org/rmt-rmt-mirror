fun bare(n: Int) { for (i in 0..n) if (i == 3) break else println(i) }
fun bareList(xs: List<Int>) { for (x in xs) if (x < 0) break else println(x) }
fun bareContinue(n: Int) { for (i in 0..n) if (i == 3) continue else println(i) }
fun bareWhile(n: Int) { var i = 0; while (i < n) if (i == 3) break else println(i++) }
fun blockSum(n: Int): Int { var t = 0; for (i in 0 until n) { if (i > 4) break else t += i }; return t }
fun main() { bare(5); bareList(listOf(1, -1, 2)); bareContinue(4); bareWhile(6); println(blockSum(10)) }
