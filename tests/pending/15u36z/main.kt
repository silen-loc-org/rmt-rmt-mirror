// try/catch/finally with return, continue and break inside a for loop; a try expression; a finally that changes a local
// while the loop returns; a while(true) with return in try and an increment in finally.
fun find(xs: List<String>, target: String): Int {
    for (i in xs.indices) {
        try {
            if (xs[i] == target) return i
            val n = xs[i].toInt()
            if (n < 0) continue
            if (n > 100) break
        } catch (e: NumberFormatException) {
            if (xs[i].isEmpty()) return -2
            continue
        } finally {
            println("checked $i")
        }
    }
    return -1
}

fun tryValue(s: String): Long {
    return try {
        s.toLong() * 2
    } catch (e: NumberFormatException) {
        -1L
    } finally {
        println("tv $s")
    }
}

fun countdown(): Int {
    var k = 0
    while (true) {
        try {
            k++
            if (k == 1) return k * 100
        } finally {
            k += 10
        }
    }
}

fun main() {
    println(find(listOf("1", "x", "-5", "200", "9"), "9"))
    println(find(listOf("a", "", "7"), "zz"))
    println(find(listOf("3", "4"), "4"))
    println(tryValue("21"))
    println(tryValue("q"))
    println(countdown())
}
