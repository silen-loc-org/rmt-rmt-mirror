fun v2(n: Int) {
    run {
        for (i in 0..n) println(i)
    }
}

fun v3(n: Int) {
    run {
        var k = n
        while (k > 0) {
            println(k)
            k--
        }
    }
}

fun main() {
    v2(2)
    v3(2)
}
