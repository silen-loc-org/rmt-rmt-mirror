class BusError(val id: Int) : RuntimeException("x")

fun p1(list: MutableList<String>) {
    try {
        list.size
    } catch (e: Exception) {
        val err = BusError(1)
        list.add("a")
    }
}

fun p2(list: MutableList<String>) {
    try {
        list.size
    } catch (e: Exception) {
        val err = BusError(1)
        println(err.id)
    }
}

fun p3(list: MutableList<String>) {
    var x = 0
    try {
        list.size
    } catch (e: Exception) {
        val err = BusError(1)
        x = err.id
    }
    println(x)
}

fun p4(list: MutableList<String>): Int {
    val r = try {
        list.size
    } catch (e: Exception) {
        val err = BusError(1)
        err.id
    }
    return r
}

fun p5(list: MutableList<String>): Int {
    try {
        list.size
    } catch (e: Exception) {
        val err = BusError(1)
        return err.id
    }
    return 0
}

fun p6(list: MutableList<String>) {
    try {
        list.size
    } catch (e: Exception) {
        val err = BusError(1)
        throw err
    }
}

fun p7(list: MutableList<String>) {
    try {
        list.size
    } catch (e: Exception) {
        val err = BusError(1)
        list.size
    }
}

fun p8(list: MutableList<String>) {
    try {
        list.size
    } catch (e: Exception) {
        val err = BusError(1)
        list.add("a")
        list.add("b")
    }
}

fun p9(list: MutableList<String>) {
    if (list.isEmpty()) {
        val err = BusError(1)
        list.add("a")
    }
}
