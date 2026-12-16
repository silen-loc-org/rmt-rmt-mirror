fun main() {
    val store: MutableMap<String, Any?> = mutableMapOf("count" to 1, "size" to 10L)
    var count: Int by store
    var size: Long by store
    println(count)
    count = 4
    size = 12L
    println(count)
    println(size)
    println(store["count"])
    println(store["size"])
    println(store.size)
    runFill()
}

fun fill(target: MutableMap<String, Any?>) {
    var level: Int by target
    level = 9
    println(level)
}

fun runFill() {
    val map: MutableMap<String, Any?> = mutableMapOf("level" to 0)
    fill(map)
    println(map["level"])
}
