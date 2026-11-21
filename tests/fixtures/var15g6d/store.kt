var base = 10
var name: String = "a"
private var secret = 3
var label: String? = null

fun twist(): Int {
    secret = secret * 2
    secret -= 1
    return secret
}
