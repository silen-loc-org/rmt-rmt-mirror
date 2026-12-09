fun a(s: String): String {
    try {
        if (s.isEmpty()) return "e"
        return s + "!"
    } finally {
        println("f")
    }
}

fun b(xs: List<Int>): Int {
    for (x in xs) {
        try {
            if (x > 1) return x
        } finally {
            println(x)
        }
    }
    return -1
}

fun c(n: Int): Int {
    var m = n
    while (m > 0) {
        try {
            if (m == 2) break
        } finally {
            println(m)
        }
        println("after")
        m--
    }
    return m
}

fun e(n: Int) {
    try {
        if (n > 0) return
        println("no")
    } finally {
        println("e")
    }
}

fun g(n: Int): Long {
    try {
        if (n > 0) return n.toLong()
    } finally {
        println("g")
    }
    return 0L
}

fun h(n: Int): Int {
    try {
        if (n > 0) return n
        println("h")
    } finally {
        println("hf")
        if (n == 7) return 99
    }
    return 3
}

fun main() {
    println(a(""))
    println(a("x"))
    println(b(listOf(1, 2, 3)))
    println(c(4))
    e(1)
    e(0)
    println(g(2))
    println(h(7))
    println(h(0))
}
