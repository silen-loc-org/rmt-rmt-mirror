fun one(): Long = 5.let { it + 1L }

fun two(): Long {
    val x = 5.let { it + 1L }
    return x
}

fun three(): Int {
    return 5.let { it + 1 }
}

fun main() {
    println(5.let { it + 1L })
    println(5.also { }.let { it + 2L })
    println(5.let { it + 1 })
    println(one())
    println(two())
    println(three())
    val y = 7.let { it * 3 }
    println(y)
    println("v=" + 4.let { it - 1 })
}
