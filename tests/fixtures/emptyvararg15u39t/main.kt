fun declared(): Int {
    val out = sortedSetOf<String>()
    return out.size
}

fun declaredAfter(): Int {
    val n = 1
    val out = sortedSetOf<String>()
    return out.size + n
}

fun varDecl(): Int {
    var out = sortedSetOf<String>()
    out = sortedSetOf<String>()
    return out.size
}

fun returned(): Int {
    return sortedSetOf<String>().size
}

fun returnedSet(): Set<String> {
    return sortedSetOf<String>()
}

fun arrayLength(): Int {
    val out = arrayOf<String>().size
    return out
}

fun main() {
    println(declared())
    println(declaredAfter())
    println(varDecl())
    println(returned())
    println(returnedSet())
    println(arrayLength())
}
