fun ints(n: Int): Int {
    var x = n
    x++
    ++x
    x--
    --x
    return x
}

fun intValues(n: Int): Int {
    var x = n
    val y = x++
    val z = ++x
    println(x++)
    println(++x)
    return y + z
}

fun longs(n: Long): Long {
    var x = n
    x++
    ++x
    x--
    --x
    val y = x++
    val z = ++x
    return y + z + x
}

fun shorts(n: Short): Short {
    var x = n
    x++
    --x
    val y = x++
    return y
}

fun bytes(n: Byte): Byte {
    var x = n
    x++
    val y = ++x
    return y
}

fun chars(n: Char): Char {
    var x = n
    x++
    val y = x++
    return y
}

fun doubles(n: Double): Double {
    var x = n
    x++
    val y = --x
    return y
}

fun floats(n: Float): Float {
    var x = n
    x--
    val y = x++
    return y
}

fun loop(n: Int): Int {
    var i = 0
    var total = 0
    while (i < n) {
        total += i++
        total = total + i--
        i++
    }
    return total
}

fun main() {
    println(ints(3))
    println(intValues(4))
    println(longs(3L))
    println(shorts(3).toInt())
    println(bytes(3).toInt())
    println(chars('a'))
    println(doubles(2.0))
    val f = floats(2.0f)
    println(f)
    println(loop(5))
}
