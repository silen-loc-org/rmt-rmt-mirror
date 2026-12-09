fun main() {
    val arr = arrayOf("x", "y")
    arr[1] = "z"
    println(arr.toList())
    val ia = IntArray(3)
    ia[2] = 9
    println(ia.sum())
    val xs = mutableListOf(3, 1, 2)
    xs.sort()
    println(xs)
}
