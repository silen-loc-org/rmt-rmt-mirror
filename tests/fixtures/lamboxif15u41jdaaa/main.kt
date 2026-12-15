var total = 0

fun main() {
    var hits = 0
    val bump = { hits++ }
    val s = "axbxcx"
    for (ch in s) {
        if (ch == 'x') bump()
    }
    if (hits > 2) bump()
    total = hits
    println(total)
    println(hits)
}
