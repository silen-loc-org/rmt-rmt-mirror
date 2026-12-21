fun v1(n: Int): Any? {
    val u = run {
        for (i in 0..n) println(i)
    }
    return u
}

fun v2(n: Int) {
    run {
        for (i in 0..n) println(i)
    }
}

fun v3(n: Int): Any? {
    val u = run {
        var k = n
        while (k > 0) {
            println(k)
            k--
        }
    }
    println(u)
    return null
}

fun v4(n: Int): Any? {
    val u = run {
        val a = n
        println(a)
    }
    return u
}

fun v5(n: Int): String {
    val u = run {
        do {
            println(n)
        } while (n > 5)
    }
    return "u=$u"
}

fun main() {
    println(v1(1))
    v2(2)
    println(v3(2))
    println(v4(3))
    println(v5(4))
}
