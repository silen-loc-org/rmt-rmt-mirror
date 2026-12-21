fun f(): Boolean = true

fun na(c: Boolean): Int = when (val x = c) {
    true -> if (x) 1 else 2
    else -> 3
}

fun nb(c: Boolean, d: Boolean): String {
    val r = when (val x = c && d) {
        true -> "both $x"
        false -> "not"
    }
    return r
}

fun nc(c: Boolean) {
    when (val x = !c) {
        true, false -> println("any $x")
    }
}

fun nd(): Int = when (val x = f()) {
    else -> if (x) 4 else 5
}

fun ne(p: Int): Int {
    return when (val x = p > 1) {
        false -> 6
        true -> 7
    }
}

fun nf(c: Boolean): Result<Int> = runCatching {
    when (val x = c) {
        true -> if (x) 8 else error("no")
        else -> error("no $x")
    }
}

fun ng(c: Boolean): () -> String = {
    when (val x = c) {
        true -> "lam $x"
        else -> "lam-else"
    }
}

fun nh(c: Boolean) {
    for (i in 0..2) {
        when (val x = c) {
            true -> {
                if (i == 1) break
                println("t$i$x")
            }
            false -> continue
        }
        println("end $i")
    }
}

fun main() {
    println(na(true))
    println(na(false))
    println(nb(true, true))
    println(nb(true, false))
    nc(true)
    println(nd())
    println(ne(2))
    println(ne(0))
    println(nf(true))
    println(nf(false))
    println(ng(true)())
    println(ng(false)())
    nh(true)
    nh(false)
}
