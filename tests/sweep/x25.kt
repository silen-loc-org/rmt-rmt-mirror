fun process(xs: List<Int>): Int { var acc = 0; for (x in xs) { if (x < 0) continue; if (x > 100) break; acc += x }; return acc }
fun main() { println(process(listOf(1, -2, 3, 200, 5))) }
