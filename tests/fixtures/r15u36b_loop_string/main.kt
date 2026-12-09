fun main() {
    var x: String? = "qq"
    while (x != null) {
        println(x.length)
        x = if (x.length > 3) null else x + "z"
    }
    println(x)
}
