// Row 15u11f: `print` of a literal, a template, a concatenation and a call result (kotlinc: compute, `getstatic`, `swap`).
fun label(name: String, n: Int) {
    for (i in 0 until n) {
        print("$name=$i ")
        print(name + "!")
    }
    print(name.uppercase())
    println("|$n")
}

fun total(values: List<Int>): Int {
    var sum = 0
    for (v in values) {
        print("v" + v)
        sum += v
    }
    print(" sum ")
    println(sum)
    return sum
}

fun main() {
    print("start ")
    print("a")
    label("x", 2)
    total(listOf(1, 2, 3))
    print("end")
    println("")
}
