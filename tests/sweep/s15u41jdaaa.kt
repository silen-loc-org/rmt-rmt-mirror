var total = 0

class Box(val n: Int)

fun main() {
    var hits = 0
    val bump = { hits++ }
    val add = { x: Int -> hits += x; hits }
    val s = "axbxcxdx"
    for (ch in s) {
        if (ch == 'x') bump()
        if (ch == 'd') add(3)
    }
    if (hits > 2) bump()
    total = hits
    println(total)
    println(hits)
    var k = 0
    val inc = { k += 2; k }
    for (i in 0 until 5) if (i % 2 == 0) inc()
    println(k)
    val b = Box(7)
    if (b.n > 3) add(b.n)
    println(hits)
}
