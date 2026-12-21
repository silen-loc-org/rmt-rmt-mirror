fun f(): Boolean = true

fun a1(c: Boolean) {
    when (val x = c) {
        true -> println(x)
        else -> println("n")
    }
}

fun a2(c: Boolean) {
    when (val x = c) {
        true -> println("t")
        else -> println("n")
    }
}

fun a3(c: Boolean): Int = when (val x = c) {
    true -> 1
    else -> 2
}

fun a4(c: Boolean): String {
    val r = when (val x = c) {
        true -> "y$x"
        else -> "n"
    }
    return r
}

fun a5(c: Boolean) {
    when (val x = f()) {
        true -> println(x)
        false -> println("f")
    }
}

fun a6(c: Boolean) {
    when (c) {
        else -> println("e")
    }
}

fun a7(c: Boolean) {
    when (val x = c) {
        else -> println("e$x")
    }
}

fun a8(c: Boolean) {
    when (val x = c) {
        true -> println("a")
        false -> println("b")
    }
}

fun a9(c: Boolean): Int = when (val x = c) {
    true, false -> 1
    else -> 2
}

fun a10(c: Boolean): Int {
    return when (val x = c) {
        false -> 3
        else -> 4
    }
}

fun b1(c: Boolean) {
    when (c) {
        else -> println("e")
    }
}

fun b2() {
    when (f()) {
        else -> println("e")
    }
}

fun b3(c: Boolean) {
    when (val x = c) {
        else -> println("e")
    }
}

fun b4() {
    when (val x = f()) {
        else -> println("e")
    }
}

fun b5(c: Boolean) {
    when (c) {
        else -> println(c)
    }
}

fun b7(c: Boolean): Int = when (c) {
    else -> 8
}

fun b9(c: Boolean): Int {
    val r = when (c) {
        else -> 1
    }
    return r
}

fun b10(c: Boolean) {
    when (val x = c) {
        else -> println(x)
    }
}

fun b11(c: Boolean): Int = when (val x = f()) {
    else -> 9
}

fun main() {
    a1(true)
    a2(true)
    println(a3(true))
    println(a4(true))
    a5(true)
    a6(true)
    a7(true)
    a8(true)
    println(a9(true))
    println(a10(true))
    b1(true)
    b2()
    b3(true)
    b4()
    b5(true)
    println(b7(true))
    println(b9(true))
    b10(true)
    println(b11(true))
}
