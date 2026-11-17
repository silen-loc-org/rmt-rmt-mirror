fun names(items: List<String>): String {
    var out = ""
    for (item in items) {
        out = out + item
    }
    return out
}

fun total(values: Array<String>): Int {
    var count = 0
    for (value in values) {
        count = count + value.length
    }
    return count
}

fun main(args: Array<String>) {
    println(names(listOf("a", "b")))
    println(total(args))
}
