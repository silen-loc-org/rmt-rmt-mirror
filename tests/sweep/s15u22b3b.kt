fun st(c: Boolean) {
    when (c) {
        true -> println("a")
        false -> println("b")
    }
}

fun st2(c: Boolean) {
    when (c) {
        true -> println("a")
        else -> println("b")
    }
}

fun ex(c: Boolean): Int = when (c) {
    true -> 1
    else -> 2
}

fun vl(c: Boolean): Int {
    val x = when (c) {
        true -> 1
        else -> 2
    }
    return x
}

fun rc(c: Boolean): Result<Int> = runCatching {
    when (c) {
        true -> 1
        else -> error("no")
    }
}

fun rn(c: Boolean): String? = run {
    when (c) {
        true -> "a"
        else -> "b"
    }
}

fun q2(c: Boolean) {
    when (c) {
        false -> println("a")
        true -> println("b")
    }
}

fun q3(c: Boolean): Int = when (c) {
    true -> 1
    false -> 2
}

fun q4(c: Boolean): Int = when (c) {
    false -> 1
    else -> 2
}

fun q5(p: Int): Int {
    val c = p > 1
    return when (c) {
        true -> 1
        else -> 2
    }
}

fun q6(c: Boolean): Int = when (c) {
    true, false -> 1
    else -> 2
}

fun q7(c: Boolean, d: Boolean): Int {
    val x = when (c) {
        true -> 1
        else -> 2
    }
    return x + when (d) {
        false -> 3
        true -> 4
    }
}

fun r1(c: Boolean): Int {
    when (c) {
        true -> return 1
        false -> return 2
    }
}

fun b1(c: Boolean): String {
    var s = ""
    for (i in 0..2) {
        when (c) {
            true -> {
                s += "t"
                if (i == 1) break
            }
            false -> {
                s += "f"
                continue
            }
        }
        s += "."
    }
    return s
}

fun n1(c: Boolean, d: Boolean): Int = when (c) {
    true -> when (d) {
        true -> 1
        false -> 2
    }
    false -> 3
}

fun blk(c: Boolean): Int = when (c) {
    true -> {
        val y = 5
        y + 1
    }
    else -> {
        0
    }
}

fun g1(p: Int): Int = when (p > 1) {
    true -> 1
    false -> 2
}

fun g2(p: Int): Int {
    return when (p > 1) {
        true -> 3
        else -> 4
    }
}

fun g3(c: Boolean): Int = when (!c) {
    true -> 1
    else -> 2
}

fun cap(c: Boolean): () -> Int = { when (c) { true -> 1; else -> 2 } }

fun w(c: Boolean) {
    val h: String? = run {
        when (c) {
            true -> "a"
            else -> "b"
        }
    }
    println(h ?: "n")
}

fun main() {
    st(true)
    st2(false)
    println(ex(true))
    println(vl(false))
    println(rc(true))
    println(rn(false))
    q2(false)
    println(q3(true))
    println(q4(false))
    println(q5(3))
    println(q6(false))
    println(q7(true, false))
    println(r1(true))
    println(b1(true))
    println(n1(true, false))
    println(blk(false))
    println(g1(2))
    println(g2(0))
    println(g3(true))
    println(cap(true)())
    w(true)
}
