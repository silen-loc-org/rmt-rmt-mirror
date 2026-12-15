fun classify(s: String): Int {
    var r = 0
    if (s == "aa" || s == "bb") r = 1 else if (s == "cc") r = 2 else r = 3
    return r
}

fun early(s: String): String {
    if (s == "red" || s == "blue") return "cool"
    else if (s == "yellow") return "warm"
    else return "none"
}

fun noElse(s: String): String {
    var out = "x"
    if (s == "one" || s == "two") out = "num"
    else if (s == "three") out = "more"
    return out
}

fun inLoop(words: Array<String>): String {
    var out = ""
    for (w in words) {
        if (w == "ab" || w == "cd") out += "[$w]"
        else if (w == "ef") out += "E"
        else out += w.length
    }
    return out
}

fun main() {
    println(classify("aa"))
    println(classify("bb"))
    println(classify("cc"))
    println(classify("zz"))
    println(early("red"))
    println(early("blue"))
    println(early("yellow"))
    println(early("green"))
    println(noElse("one"))
    println(noElse("three"))
    println(noElse("four"))
    println(inLoop(arrayOf("ab", "ef", "xyz", "cd")))
}
