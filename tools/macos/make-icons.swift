// CC0 artwork for the Voxy desktop tools and reference games.
// Run with "swift tools/macos/make-icons.swift NEW_DIRECTORY".
import CoreGraphics
import Foundation
import ImageIO

enum Brand: String, CaseIterable { case voxy, relay, river, atelier }
let srgb = CGColorSpace(name: CGColorSpace.sRGB)!
func rgb(_ hex: Int, _ alpha: CGFloat = 1) -> CGColor {
    let c = [CGFloat((hex >> 16) & 255)/255, CGFloat((hex >> 8) & 255)/255,
             CGFloat(hex & 255)/255, alpha]
    return CGColor(colorSpace: srgb, components: c)!
}
func tile(_ brand: Brand, _ pixels: Int) -> CGImage {
    let canvas = CGContext(data: nil, width: pixels, height: pixels, bitsPerComponent: 8,
        bytesPerRow: 0, space: srgb, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    let scale = CGFloat(pixels) / 1024
    canvas.scaleBy(x: scale, y: scale)
    canvas.setLineCap(.round)
    canvas.setLineJoin(.round)
    func layer(_ body: () -> Void) {
        canvas.saveGState()
        body()
        canvas.restoreGState()
    }
    func fill(_ path: CGPath, _ from: Int, _ to: Int, _ top: CGFloat = 816, _ bottom: CGFloat = 202) {
        layer {
            canvas.addPath(path)
            canvas.clip()
            let ramp = CGGradient(colorsSpace: srgb, colors: [rgb(from), rgb(to)] as CFArray, locations: [0,1])!
            canvas.drawLinearGradient(ramp, start: CGPoint(x:440,y:top), end: CGPoint(x:580,y:bottom),
                                      options:[.drawsBeforeStartLocation,.drawsAfterEndLocation])
        }
    }
    func polygon(_ coords: [(CGFloat,CGFloat)]) -> CGPath {
        let path = CGMutablePath()
        path.addLines(between: coords.map {CGPoint(x:$0.0,y:$0.1)})
        path.closeSubpath()
        return path
    }
    let plate = CGPath(roundedRect:CGRect(x:100,y:100,width:824,height:824),cornerWidth:188,cornerHeight:188,transform:nil)
    let palette:(Int,Int) = switch brand {
    case .voxy: (0x26353B,0x0C141C)
    case .relay: (0x286498,0x101B52)
    case .river: (0x166D79,0x0B3346)
    case .atelier: (0x473B55,0x271D32)
    }
    layer {
        canvas.setShadow(offset:CGSize(width:0,height:-12*scale), blur:27*scale, color:rgb(0,0.26))
        canvas.setFillColor(rgb(palette.1))
        canvas.addPath(plate)
        canvas.fillPath()
    }
    fill(plate,palette.0,palette.1,924,100)
    canvas.addPath(plate)
    canvas.clip()
    canvas.setStrokeColor(rgb(0xffffff,0.12))
    canvas.setLineWidth(6)
    canvas.addPath(plate)
    canvas.strokePath()
    switch brand {
    case .voxy:
        let gap: CGFloat = pixels <= 32 ? 26 : 14
        fill(polygon([(512,829),(788,670),(512,511),(236,670)]),0xAAFFE2,0x5DE3BF,820,510)
        fill(polygon([(236,670-gap),(512-gap/2,511-gap),(512-gap/2,195),(236,354)]),0x34C4A4,0x158581,660,195)
        fill(polygon([(512+gap/2,511-gap),(788,670-gap),(788,354),(512+gap/2,195)]),0x62F1C6,0x29AF9C,670,195)
    case .relay:
        layer {
            canvas.translateBy(x:512,y:531)
            canvas.rotate(by:-0.36)
            canvas.setLineWidth(78)
            canvas.setStrokeColor(rgb(0xD68448))
            canvas.strokeEllipse(in:CGRect(x:-173,y:-285,width:398,height:550))
            canvas.setStrokeColor(rgb(0xFFD667))
            canvas.strokeEllipse(in:CGRect(x:-200,y:-269,width:398,height:550))
        }
        fill(polygon([(156,376),(775,632),(586,345),(508,416),(357,312),(390,416)]),0xffffff,0x74E2E1,610,310)
        fill(polygon([(390,416),(775,632),(508,416),(357,312)]),0x51CCDA,0x287AAE,535,300)
    case .river:
        fill(polygon([(80,500),(322,744),(464,568),(650,791),(945,433),(945,75),(80,75)]),0x8BD9A5,0x156366)
        fill(polygon([(80,383),(215,506),(405,404),(608,533),(948,447),(948,80),(80,80)]),0x4FB6BF,0x145383,540,100)
        for i in 0..<5 {
            let y=CGFloat(213+i*75), x=CGFloat(496+i*28), w=CGFloat(217-i*24)
            fill(polygon([(x-w,y),(x+w,y),(x+w-6,y+48),(x-w+39,y+48)]),0xFFE19C,0xE9974F,555,210)
        }
        canvas.setFillColor(rgb(0xFFE59A))
        canvas.fillEllipse(in:CGRect(x:265,y:650,width:138,height:138))
    case .atelier:
        let knot = CGMutablePath()
        for i in 0...360 {
            let t=CGFloat(i)*CGFloat.pi/180
            let p=CGPoint(x:512+98*(sin(t)+2*sin(2*t)),y:528-98*(cos(t)-2*cos(2*t)))
            if i==0 {knot.move(to:p)} else {knot.addLine(to:p)}
        }
        knot.closeSubpath()
        canvas.addPath(knot)
        canvas.setStrokeColor(rgb(0xB05649))
        canvas.setLineWidth(86)
        canvas.strokePath()
        canvas.translateBy(x:-14,y:22)
        fill(knot.copy(strokingWithWidth:84,lineCap:.round,lineJoin:.round,miterLimit:2),0xFFF2CB,0xE89366)
    }
    return canvas.makeImage()!
}
guard CommandLine.arguments.count == 2 else {fatalError("Supply a new output directory")}
let root=URL(fileURLWithPath:CommandLine.arguments[1])
try FileManager.default.createDirectory(at:root,withIntermediateDirectories:false)
for brand in Brand.allCases {
    let dir=root.appendingPathComponent(brand.rawValue+".iconset")
    try FileManager.default.createDirectory(at:dir,withIntermediateDirectories:false)
    for n in [16,32,128,256,512] {
        for scale in 1...2 {
            let name="icon_\(n)x\(n)"+(scale==1 ? "" : "@2x")+".png"
            let url=dir.appendingPathComponent(name)
            let sink=CGImageDestinationCreateWithURL(url as CFURL,"public.png" as CFString,1,nil)!
            CGImageDestinationAddImage(sink,tile(brand,n*scale),nil)
            if !CGImageDestinationFinalize(sink){fatalError("Could not finish icon")}
        }
    }
}
