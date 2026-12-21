class M {
    private val data = LongArray(8)
    operator fun get(i: Int): Long = data[i]
    operator fun set(r: Int, v: Long) {
        data[r] = v
    }
}

class Mx {
    private val data = LongArray(4)
    operator fun get(r: Int, c: Int): Long = data[r * 2 + c]
    operator fun set(r: Int, c: Int, v: Long) {
        data[r * 2 + c] = v
    }
}

class B {
    private val data = ByteArray(8)
    private val sh = ShortArray(8)
    operator fun get(i: Int): Byte = data[i]
    operator fun set(r: Int, v: Byte) {
        data[r] = v
    }
    operator fun get(i: Int, j: Int): Short = sh[i]
    operator fun set(i: Int, j: Int, v: Short) {
        sh[i] = v
    }
}

fun main() {
    val m = M()
    m[2] = 3
    m.set(0, 1)
    m[1] = 4L
    m[2] += 3
    println(m[2])
    val x = Mx()
    x[0, 0] = 1
    x[1, 1] = 2L
    println(x[0, 0] + x[1, 1])
    val b = B()
    b[1] = 3
    b[0, 0] = 2
    println(b[1])
    println(b[0, 0])
    val map = mutableMapOf<String, Long>()
    map["k"] = 3
    println(map["k"])
}
