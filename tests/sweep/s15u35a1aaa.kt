fun fill(target: MutableMap<String, Any?>) {
    var name: String by target
    name = "filled"
    println(name)
    var flag: Boolean by target
    flag = true
    println(flag)
}

fun main() {
    val store: MutableMap<String, Any?> = mutableMapOf("name" to "start", "flag" to false, "ratio" to 0.5, "letter" to 'a', "w" to 1.5f, "b" to 1.toByte(), "sh" to 2.toShort(), "any" to 0)
    var name: String by store
    name = "x"
    println(name)
    var ratio: Double by store
    ratio = 2.75
    println(ratio)
    var letter: Char by store
    letter = 'z'
    println(letter)
    var w: Float by store
    w = 3.5f
    println(w)
    var b: Byte by store
    b = 9
    println(b)
    var sh: Short by store
    sh = 10
    println(sh)
    var any: Any? by store
    any = "stored"
    println(any)
    println(store["name"])
    println(store["letter"])
    println(store.size)
    fill(store)
    println(store["name"])
    println(store["flag"])
}
